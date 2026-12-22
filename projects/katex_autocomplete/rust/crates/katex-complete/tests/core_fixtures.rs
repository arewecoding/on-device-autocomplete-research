//! Runs `rust/fixtures/grammar/*.jsonl` through the grammar state. `KaTeX`
//! agrees with every line (`rust/oracle/check-fixtures.mjs`).

use std::fmt::Write as _;
use std::hint::black_box;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use katex_complete::grammar::{Grammar, Strictness, feed_source};
use katex_complete::{MathMode, Terminal, next_token};

/// Fixtures that need a construct the core machine does not read yet, with the
/// task that adds it. Valid ones are refused for now; invalid ones must never
/// be accepted, and are checked like any other.
const OUT_OF_SCOPE: &[(&str, &str)] = &[
    (
        "\\raisebox1em xy",
        "design 13: KaTeX loses a token to its lookahead",
    ),
    ("\\begin{array}{c}a&b\\end{array}", "T6: environments"),
    ("\\begin{array}{cc}a&b&c&d\\end{array}", "T6: environments"),
    ("\\begin{darray}{l}1&2\\end{darray}", "T6: environments"),
    ("\\begin{array}{c|c}a&b&c&d\\end{array}", "T6: environments"),
    ("\\begin{array}{c}a\\\\b&c\\end{array}", "T6: environments"),
    (
        "\\tmspace{+}{1em}{1em}",
        "not modelled: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\text{\\tmspace{+}{1mu}{1mu}}",
        "not modelled: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\text{\\tmspace{+}{1em}{1mu}}",
        "not modelled: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\tmspace{+}{1mu}{1em}",
        "not modelled: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\text{\\tmspace{+}{1mu}{1em}}",
        "not modelled: \\tmspace splices its sizes unbraced",
    ),
    (
        "\\tmspace{+}{1mu}{1mu}",
        "not modelled: \\tmspace splices its sizes unbraced",
    ),
    ("x \\tag{a b}", "T6: tags"),
    (
        "\\Braket{x \\middle\\vert y}",
        "T7: braket walkers and their expansion budget",
    ),
    (
        "\\Braket{x | y}",
        "T7: braket walkers and their expansion budget",
    ),
    ("\\def\\a{\\left(}\\a x\\right)", "T7: definitions"),
    ("\\def\\a{bc}\\frac\\a d", "T7: definitions"),
    ("\\def\\a{bc} x^\\a", "T7: definitions"),
    ("\\def[x]{x}", "T7: definitions"),
    ("\\def\\a#1{#1^2}\\a{x}", "T7: definitions"),
    ("\\gdef\\a{x}\\a", "T7: definitions"),
    ("\\edef\\a{x}\\a", "T7: definitions"),
    ("\\xdef\\a{x}\\a", "T7: definitions"),
    ("\\def\\a{\\def}", "T7: definitions"),
    ("\\def\\a{x^}", "T7: definitions"),
    ("\\newcommand{\\foo}{x}\\foo", "T7: definitions"),
    ("\\newcommand\\foo[1]{#1}\\foo{x}", "T7: definitions"),
    ("\\renewcommand\\frac{x}\\frac", "T7: definitions"),
    ("\\providecommand\\foo{x}\\foo", "T7: definitions"),
    ("\\providecommand\\frac{x}\\frac12", "T7: definitions"),
    ("\\let\\a=b \\a", "T7: definitions"),
    ("\\let\\a b \\a", "T7: definitions"),
    ("\\futurelet\\a b c", "T7: definitions"),
    ("\\global\\def\\a{x}\\a", "T7: definitions"),
    ("\\long\\def\\a{x}\\a", "T7: definitions"),
    ("\\left. \\def\\a{x} \\right. \\a", "T7: definitions"),
    ("\\def\\a[#1]{#1}\\a[x]", "T7: definitions"),
    ("\\begin{array}{lcr|:} a \\end{array}", "T6: environments"),
    ("\\begin{subarray}{c} a \\end{subarray}", "T6: environments"),
    ("\\begin{subarray}{} a \\end{subarray}", "T6: environments"),
    ("\\begin{matrix*}[r] a \\end{matrix*}", "T6: environments"),
    ("\\begin{alignat}{} a \\end{alignat}", "T6: environments"),
    ("\\begin{alignat}{2} a \\end{alignat}", "T6: environments"),
    ("x \\tag*{a}", "T6: tags"),
    ("\\begin{equation} a \\end{equation}", "T6: environments"),
    ("\\begin{equation*} a \\end{equation*}", "T6: environments"),
    ("\\begin{align} a \\end{align}", "T6: environments"),
    ("\\begin{align*} a \\end{align*}", "T6: environments"),
    ("\\begin{gather} a \\end{gather}", "T6: environments"),
    ("\\begin{gather*} a \\end{gather*}", "T6: environments"),
    ("\\begin{split} a \\end{split}", "T6: environments"),
    ("\\begin{alignat}{1} a \\end{alignat}", "T6: environments"),
    ("\\begin{alignat*}{1} a \\end{alignat*}", "T6: environments"),
    ("\\begin{CD} A @>>> B \\end{CD}", "T6: CD"),
    ("\\begin{array}{c|c} a&b&c \\end{array}", "T6: environments"),
    ("\\begin{array}{} a&b&c&d \\end{array}", "T6: environments"),
    ("\\begin{array}{cc} a&b&c \\end{array}", "T6: environments"),
    ("\\begin{darray}{c} a&b \\end{darray}", "T6: environments"),
    ("\\begin{alignat}{1} a&b \\end{alignat}", "T6: environments"),
    (
        "\\begin{alignat}{0} a&b&c \\end{alignat}",
        "T6: environments",
    ),
    (
        "\\begin{alignedat}{1} a&b \\end{alignedat}",
        "T6: environments",
    ),
    (
        "\\begin{matrix} a&b&c&d&e \\end{matrix}",
        "T6: environments",
    ),
    (
        "\\begin{matrix} a\\\\ [x] \\end{matrix}",
        "T6: environments",
    ),
    ("\\begin{matrix} a\\cr b \\end{matrix}", "T6: environments"),
    (
        "\\begin{matrix} a\\cr[1em] b \\end{matrix}",
        "T6: environments",
    ),
    (
        "\\begin{matrix} {a\\cr b} \\end{matrix}",
        "T6: environments",
    ),
    (
        "\\begin{array}{c} \\hline a \\end{array}",
        "T6: environments",
    ),
    (
        "\\begin{array}{c} \\relax \\hline a \\\\ \\hdashline b \\end{array}",
        "T6: environments",
    ),
    (
        "\\begin{array}{c} \\hline \\hline a \\end{array}",
        "T6: environments",
    ),
    ("a \\tag{1}", "T6: tags"),
    (
        "\\begin{align} a \\tag{1} \\\\ b \\tag{2} \\end{align}",
        "T6: environments",
    ),
    (
        "\\begin{gather} a \\tag{1} \\\\ b \\tag{2} \\end{gather}",
        "T6: environments",
    ),
    ("\\begin{CD} A @<<< B \\end{CD}", "T6: CD"),
    ("\\begin{CD} A @AAA B \\end{CD}", "T6: CD"),
    ("\\begin{CD} A @VVV B \\end{CD}", "T6: CD"),
    ("\\begin{CD} A @= B \\\\ @| @. \\end{CD}", "T6: CD"),
    ("\\begin{CD} A @>{@>>>}>> B \\end{CD}", "T6: CD"),
    ("\\text{$x^2$}", "T6: math inside text"),
    ("\\text{\\(x\\)}", "T6: math inside text"),
    ("\\def\\x#1{}", "T7: definitions"),
    ("\\let\\a\\relax", "T7: definitions"),
    ("\\begin{matrix}\\end{matrix}", "T6: environments"),
    ("\\begin{aligned}\\end{aligned}", "T6: environments"),
    ("\\begin{CD}@.\\end{CD}", "T6: CD"),
    (
        "\\pmod\\frac12",
        "design 13: depends on the lookahead of the expansion",
    ),
];

struct Fixture {
    source: String,
    display: bool,
    valid: bool,
    strict: Option<Strictness>,
}

/// The string that starts after the quote at the start of `text`.
fn json_string(text: &str) -> Option<String> {
    let mut chars = text.strip_prefix('"')?.chars();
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

fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("\"{name}\":");
    // Quotes inside a source are escaped, so this cannot match in one.
    let at = line.find(&key)? + key.len();
    Some(line[at..].trim_start())
}

fn fixtures() -> Vec<Fixture> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/grammar");
    let mut paths: Vec<_> = std::fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("{}: {e}", directory.display()))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    paths.sort();
    let mut all = Vec::new();
    for path in paths {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let parse = || {
                Some(Fixture {
                    source: json_string(field(line, "source")?)?,
                    display: field(line, "display")?.starts_with("true"),
                    valid: field(line, "valid")?.starts_with("true"),
                    strict: match field(line, "strict") {
                        None => None,
                        Some(value) => Some(match json_string(value)?.as_str() {
                            "error" => Strictness::Error,
                            _ => Strictness::Default,
                        }),
                    },
                })
            };
            all.push(parse().unwrap_or_else(|| panic!("bad fixture {line}")));
        }
    }
    assert!(!all.is_empty());
    all
}

fn grammar(display: bool, strictness: Strictness) -> Arc<Grammar> {
    let mode = if display {
        MathMode::Display
    } else {
        MathMode::Inline
    };
    Grammar::new(mode, strictness, &[]).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn fixtures_agree_with_the_core_machine() {
    let mut failures = String::new();
    let (mut passed, mut skipped) = (0, 0);
    for fixture in fixtures() {
        let out_of_scope = OUT_OF_SCOPE.iter().any(|&(s, _)| s == fixture.source);
        let settings = match fixture.strict {
            Some(one) => vec![one],
            None => vec![Strictness::Error, Strictness::Default],
        };
        for strictness in settings {
            let mut state = grammar(fixture.display, strictness).start();
            let result = feed_source(&mut state, &fixture.source);
            let accepted = result.is_ok() && state.is_complete();
            if out_of_scope && fixture.valid && !accepted {
                skipped += 1;
            } else if accepted == fixture.valid {
                passed += 1;
            } else {
                let _ = writeln!(
                    failures,
                    "{strictness:?} display={} valid={} {:?}: {result:?}",
                    fixture.display, fixture.valid, fixture.source
                );
            }
        }
    }
    println!("in scope passed: {passed}; out of scope skipped: {skipped}");
    assert!(failures.is_empty(), "{failures}");
}

/// Report only: how much of the corpus is read, and the time per token.
/// `cargo test --release --test core_fixtures -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
#[allow(clippy::cast_precision_loss)] // Token counts are far below 2^52.
fn corpus_coverage_and_speed() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus.jsonl");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let grammars = [
        grammar(false, Strictness::Default),
        grammar(true, Strictness::Default),
    ];
    let corpus: Vec<(String, bool)> = text
        .lines()
        .filter_map(|line| {
            let source = json_string(field(line, "source")?)?;
            Some((source, field(line, "display")?.starts_with("true")))
        })
        .collect();

    let mut accepted = Vec::new();
    for (source, display) in &corpus {
        let mut state = grammars[usize::from(*display)].start();
        if feed_source(&mut state, source).is_ok() && state.is_complete() {
            accepted.push((source, *display));
        }
    }
    println!("corpus: {} of {} accepted", accepted.len(), corpus.len());

    // The terminals each formula feeds, lexed ahead of the clock.
    let inputs: Vec<(Vec<Terminal<'_>>, bool)> = corpus
        .iter()
        .map(|(source, display)| {
            let mut state = grammars[usize::from(*display)].start();
            let mut terminals = Vec::new();
            let mut at = 0;
            while let Some(token) = next_token(source, at, state.lex_mode()) {
                if state.feed(token.terminal()).is_err() {
                    break;
                }
                terminals.push(token.terminal());
                at = token.span.end as usize;
            }
            (terminals, *display)
        })
        .collect();
    let mut tokens = 0usize;
    let start = Instant::now();
    for _ in 0..200 {
        for (terminals, display) in &inputs {
            let mut state = grammars[usize::from(*display)].start();
            for &terminal in terminals {
                black_box(state.feed(black_box(terminal))).ok();
                tokens += 1;
            }
            black_box(&state);
        }
    }
    let elapsed = start.elapsed();
    println!(
        "{tokens} tokens fed: {:.1} ns per token, state start included",
        elapsed.as_secs_f64() * 1e9 / tokens as f64
    );
}
