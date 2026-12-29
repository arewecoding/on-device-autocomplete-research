//! Enumerates the states of every literal automaton in its host command and
//! prints one prefix-gate record per prefix, for
//! `rust/oracle/check-prefixes.mjs`.
//!
//! Records are for `strict: "error"`; pass `--default` for the grammar under
//! `KaTeX`'s default, to be checked with `strict: "warn"`.
//!
//! The automata are private to the library, so this example compiles their
//! source into itself.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};

use katex_catalog::{Placement, command, environments};
use katex_complete::{MathMode, Terminal, next_token};

/// The paths the literal modules use.
mod grammar {
    pub use katex_complete::grammar::{ErrorKind, Strictness};
}

#[path = "../src/grammar/literal/mod.rs"]
mod literal;

use grammar::Strictness;
use literal::color::Color;
use literal::envname::EnvName;
use literal::number::{CharFont, CharNumber};
use literal::preamble::{Kind, Preamble};
use literal::size::{Form, Size, Units};
use literal::verbatim::{HtmlData, IncludeOptions, Verb, Verbatim};
use literal::{Automaton, Step};

/// The longest input, in chunks of the alphabet.
const DEPTH: usize = 6;
/// How many new strings of one length are kept for one host, besides those
/// that reach a new state.
const SAMPLE: usize = 250;

/// The text of a prefix and what completes it: the literal's closer, then what
/// the host command still needs.
struct Record {
    prefix: String,
    completed: String,
}

/// Appends `more`, with a space if it would otherwise lengthen a control word.
fn join(text: &str, more: &str) -> String {
    let name = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '@');
    let word = name.ends_with('\\') && name.len() < text.len();
    let letter = more.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@');
    let space = if word && letter { " " } else { "" };
    format!("{text}{space}{more}")
}

/// Feeds the tokens of `source` from byte `from` on. `None` if the automaton
/// rejects one or does not take them all.
fn feed<A: Automaton>(mut state: A, source: &str, from: usize, percent: bool) -> Option<A> {
    let mut at = 0;
    while let Some(token) = next_token(source, at, percent) {
        let (start, end) = (token.span.start as usize, token.span.end as usize);
        at = end;
        if end <= from {
            continue;
        }
        // The chunk changed the host's last token.
        if start < from || state.push(token.terminal()).ok()? == Step::Release {
            return None;
        }
    }
    Some(state)
}

/// Breadth-first over chunk strings. Keeps every state once and a
/// deterministic sample of the other strings that reach known states.
fn explore<S: Copy + Eq + Hash>(
    start: S,
    host: &str,
    chunks: &[&str],
    step: impl Fn(&str) -> Option<S>,
    mut emit: impl FnMut(&str, S),
) {
    let mut seen = HashSet::from([start]);
    let mut texts = HashSet::new();
    let mut frontier = vec![host.to_owned()];
    emit(host, start);
    for _ in 0..DEPTH {
        let mut fresh = Vec::new();
        let mut known = Vec::new();
        for text in &frontier {
            for chunk in chunks {
                let next = join(text, chunk);
                if !texts.insert(next.clone()) {
                    continue;
                }
                let Some(state) = step(&next) else { continue };
                if seen.insert(state) {
                    fresh.push((next, state));
                } else {
                    let mut hasher = DefaultHasher::new();
                    next.hash(&mut hasher);
                    known.push((hasher.finish(), next, state));
                }
            }
        }
        known.sort_unstable_by_key(|entry| entry.0);
        fresh.extend(known.into_iter().take(SAMPLE).map(|(_, t, s)| (t, s)));
        frontier = fresh
            .into_iter()
            .map(|(text, state)| {
                emit(&text, state);
                text
            })
            .collect();
    }
}

/// Runs one literal in one host. `finish` gets the final state and gives what
/// the host command still needs.
fn host<A: Automaton>(
    out: &mut Vec<Record>,
    start: A,
    host: &str,
    chunks: &[&str],
    percent: bool,
    finish: impl Fn(&A, &A) -> String,
) {
    let from = host.len();
    explore(
        start,
        host,
        chunks,
        |text| feed(start, text, from, percent),
        |text, state| {
            let mut closing = String::new();
            state.closing(&mut closing);
            let closed = join(text, &closing);
            // The closer itself must be accepted and complete the literal.
            let mut end = state;
            let mut at = 0;
            while let Some(token) = next_token(&closed, at, percent) {
                at = token.span.end as usize;
                if at > text.len() {
                    let step = end.push(token.terminal());
                    assert!(step.is_ok(), "closer of {text:?}: {closed:?} {step:?}");
                }
            }
            assert!(end.accepting(), "closer of {text:?}: {closed:?}");
            out.push(Record {
                prefix: text.to_owned(),
                completed: join(&closed, &finish(&state, &end)),
            });
        },
    );
}

fn fixed<A>(finish: &'static str) -> impl Fn(&A, &A) -> String {
    move |_, _| finish.to_owned()
}

/// The units of a command's size argument in math mode, from the catalog.
fn units(name: &str, strictness: Strictness) -> Units {
    let command = command(name).unwrap_or_else(|| panic!("missing {name}"));
    command.facts_for(strictness).units_of_size(0).math.into()
}

fn sizes(out: &mut Vec<Record>, strictness: Strictness) {
    const CHUNKS: &[&str] = &[
        "1", "0", ".", "-", "+", " ", "e", "m", "u", "p", "t", "x", "z", "i", "{", "}", "[", "]",
        "é", "%c\n",
    ];
    use Form::{Bare, Braced, Bracket, Hspace, Mandatory};
    let mut run = |prefix: &str, command: &str, form, finish: &'static str| {
        let start = Size::new(form, units(command, strictness));
        // A `[` after `\\` opens a size only if nothing is between them, which
        // is for the caller of the automaton to see.
        let adjacent = prefix.ends_with("\\\\");
        let first = out.len();
        host(out, start, prefix, CHUNKS, false, fixed(finish));
        if adjacent {
            let spaced = format!("{prefix} ");
            let mut at = 0;
            out.retain(|record| {
                at += 1;
                at <= first || !record.prefix.starts_with(&spaced)
            });
        }
    };
    for command in ["\\kern", "\\mkern", "\\mskip", "\\hskip"] {
        run(command, command, Mandatory, "");
    }
    run("\\hspace", "\\hspace", Hspace, "");
    run("\\hspace*", "\\hspace", Hspace, "");
    run("\\raisebox", "\\raisebox", Braced, "{x}");
    run("\\genfrac()", "\\genfrac", Braced, "{}{a}{b}");
    run("a\\above", "\\above", Mandatory, "b");
    run("\\rule", "\\rule", Bracket, "{}{}");
    run("a\\\\", "\\\\", Bracket, "b");
    run("\\rule1em", "\\rule", Bare, "");
    // The first slot of `\rule` decides how the second is written.
    let start = Size::new(Mandatory, units("\\rule", strictness));
    host(out, start, "\\rule", CHUNKS, false, |state, end| {
        let unbraced = state.is_unbraced() || end.is_unbraced();
        if unbraced { "1em" } else { "{}" }.to_owned()
    });
}

fn colors(out: &mut Vec<Record>) {
    const CHUNKS: &[&str] = &[
        "r", "e", "d", "a", "F", "g", "0", "1", "#", " ", "{", "}", "%c\n",
    ];
    for (prefix, finish) in [
        ("\\color", ""),
        ("\\color{", ""),
        ("\\textcolor", "{x}"),
        ("\\textcolor{", "{x}"),
        ("\\colorbox{", "{x}"),
        ("\\fcolorbox{", "{red}{x}"),
        ("\\fcolorbox{red}", "{x}"),
    ] {
        // A brace in the host is read by the automaton.
        let cut = prefix.strip_suffix('{').unwrap_or(prefix);
        let chunks: Vec<&str> = CHUNKS.to_vec();
        let from = cut.len();
        let start = feed(Color::Start, prefix, from, false).unwrap_or_default();
        explore(
            start,
            prefix,
            &chunks,
            |text| feed(Color::Start, text, from, false),
            |text, state| {
                let mut closing = String::new();
                state.closing(&mut closing);
                out.push(Record {
                    prefix: text.to_owned(),
                    completed: join(&join(text, &closing), finish),
                });
            },
        );
    }
}

fn numbers(out: &mut Vec<Record>, strictness: Strictness) {
    const CHUNKS: &[&str] = &[
        "0", "1", "3", "4", "5", "6", "8", "A", "D", "F", "a", "g", "'", "\"", "`", " ", "{", "}",
        "\\alpha", "\\{", "&", "%c\n",
    ];
    // `\char` is no script operand, so the script host has braces.
    for (prefix, finish) in [("\\char", ""), ("x^{\\char", "}"), ("\\text{\\char", "}")] {
        let first = out.len();
        let start = CharNumber::new(CharFont {
            strictness,
            text: prefix.starts_with("\\text"),
            ..CharFont::default()
        });
        host(out, start, prefix, CHUNKS, false, fixed(finish));
        // `KaTeX` counts the braces of a scanned argument before `\char` sees
        // them; the caller, which knows where it is, refuses a brace there.
        if prefix.starts_with("\\text") {
            let mut at = 0;
            out.retain(|record| {
                at += 1;
                let prefix = record.prefix.replace("%c\n", "");
                at <= first || !(prefix.contains("`{") || prefix.contains("`}"))
            });
        }
    }
    // The values around the two that do not render, and the limit.
    for digits in [
        "\"D83", "\"D835", "\"D8350", "\"1D6A", "\"1D6A3", "\"10FFF", "\"10FFFE", "11141",
        "111411", "'41777", "'153", "55", "5534", "55349", "12048",
    ] {
        let text = format!("\\char{digits}");
        let start = CharNumber::new(CharFont {
            strictness,
            ..CharFont::default()
        });
        if let Some(state) = feed(start, &text, 5, false) {
            let mut closing = String::new();
            state.closing(&mut closing);
            out.push(Record {
                completed: format!("{text}{closing}"),
                prefix: text,
            });
        }
    }
}

fn environment_finish(index: Option<u16>) -> String {
    let Some(environment) = index.and_then(|i| environments().get(usize::from(i))) else {
        return String::new();
    };
    // Every argument of an environment is a preamble or a count.
    let args = "{}".repeat(environment.args.len() - usize::from(environment.optional_args));
    format!("{args}\\end{{{}}}", environment.name)
}

fn environment_names(out: &mut Vec<Record>, mode: MathMode) {
    let mut letters: Vec<String> = environments()
        .iter()
        .flat_map(|e| e.name.chars())
        .collect::<HashSet<_>>()
        .into_iter()
        .map(String::from)
        .collect();
    letters.sort_unstable();
    letters.extend(["{", "}", " ", "q"].map(String::from));
    let chunks: Vec<&str> = letters.iter().map(String::as_str).collect();
    host(
        out,
        EnvName::begin(mode),
        "\\begin",
        &chunks,
        false,
        |_, end| environment_finish(end.environment()),
    );
    // Every prefix of every name, after `\begin` and after `\end`.
    for (index, environment) in environments().iter().enumerate() {
        let braced = format!("{{{}}}", environment.name);
        let index = u16::try_from(index).unwrap_or(u16::MAX);
        let allowed = environment.placement == Placement::Inline
            || (mode == MathMode::Display && environment.placement == Placement::DisplayOnly);
        let args = environment_finish(Some(index));
        let opening = format!("\\begin{braced}{}", args.split('\\').next().unwrap_or(""));
        let cases = [
            (EnvName::begin(mode), "\\begin".to_owned(), args.clone()),
            (
                EnvName::end(index, mode),
                format!("{opening}\\end"),
                String::new(),
            ),
        ];
        for (start, command, finish) in cases {
            // `\end` needs a `\begin` that renders in this mode.
            if command != "\\begin" && !allowed {
                continue;
            }
            for end in 0..=braced.len() {
                let text = format!("{command}{}", &braced[..end]);
                let state = feed(start, &text, command.len(), false);
                // A prefix that only display-only names have is refused inline.
                assert!(state.is_some() || !allowed, "{text:?} rejected");
                let Some(state) = state else { continue };
                let mut closing = String::new();
                state.closing(&mut closing);
                let closed = format!("{text}{closing}");
                let done = feed(start, &closed, command.len(), false);
                let finish = if command == "\\begin" {
                    environment_finish(done.and_then(EnvName::environment))
                } else {
                    finish.clone()
                };
                out.push(Record {
                    completed: format!("{closed}{finish}"),
                    prefix: text,
                });
            }
        }
    }
}

fn preambles(out: &mut Vec<Record>) {
    const CHUNKS: &[&str] = &[
        "l", "c", "r", "|", ":", " ", "{", "}", "[", "]", "1", "2", "0", "x", "%c\n",
    ];
    for (name, kind) in [
        ("array", Kind::Array),
        ("darray", Kind::Array),
        ("subarray", Kind::Subarray),
        ("matrix*", Kind::Matrix),
        ("pmatrix*", Kind::Matrix),
        ("alignedat", Kind::Alignat),
    ] {
        let prefix = format!("\\begin{{{name}}}");
        let finish = |_: &Preamble, _: &Preamble| format!("\\end{{{name}}}");
        host(out, Preamble::new(kind), &prefix, CHUNKS, false, finish);
    }
}

/// The options of `\includegraphics` are too long for single characters.
const OPTIONS: &[&str] = &[
    "[",
    "]",
    "width",
    "height",
    "totalheight",
    "alt",
    "wid",
    "=",
    "1",
    ".",
    "-",
    "em",
    "e",
    "z",
    ",",
    " ",
    "{",
    "}",
];

fn verbatims(out: &mut Vec<Record>, strictness: Strictness) {
    const CHUNKS: &[&str] = &[
        "a", "1", "%", " ", "{", "}", "\\{", "\\%", "\\\\", "\\ ", "\\alpha", "\\ne", "\\foo", "~",
        "#", "^", "_", "$", "&", "中",
    ];
    host(out, Verbatim::Start, "\\url", CHUNKS, true, fixed(""));
    host(out, Verbatim::Start, "\\href", CHUNKS, true, fixed("{x}"));
    // `\htmlData` is an error under strict.
    if strictness == Strictness::Default {
        const DATA: &[&str] = &[
            "a", "=", ",", " ", "{", "}", "\\=", "\\{", "\\alpha", "\\ne", "~", "≠", "#", "中",
            "%c\n",
        ];
        host(
            out,
            HtmlData::Start,
            "\\htmlData",
            DATA,
            false,
            fixed("{x}"),
        );
    }
    let start = IncludeOptions::default();
    host(
        out,
        start,
        "\\includegraphics",
        OPTIONS,
        false,
        fixed("{a}"),
    );
}

fn verbs(out: &mut Vec<Record>) {
    const CHUNKS: &[&str] = &["*", "|", "a", "+", " ", "{", "}", "%", "\\", "中", "\n"];
    for (command, finish) in [("\\verb", ""), ("\\text{\\verb", "}")] {
        let step = |text: &str| {
            let mut verb = Verb::Start;
            for c in text[command.len()..].chars() {
                if verb.push(c).ok()? == Step::Release {
                    return None;
                }
            }
            Some(verb)
        };
        // Not `join`: a letter after `\verb` makes another command.
        let mut frontier = vec![command.to_owned()];
        for _ in 0..=DEPTH {
            let mut next = Vec::new();
            for text in frontier {
                let Some(verb) = step(&text) else { continue };
                let mut closing = String::new();
                verb.closing(&mut closing);
                out.push(Record {
                    completed: format!("{text}{closing}{finish}"),
                    prefix: text.clone(),
                });
                next.extend(CHUNKS.iter().map(|chunk| format!("{text}{chunk}")));
            }
            // Keep the longer strings to a sample.
            let stride = next.len() / 4000 + 1;
            frontier = next.into_iter().step_by(stride).collect();
        }
    }
}

fn quote(text: &str) -> String {
    let mut json = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => json.extend(['\\', c]),
            '\n' => json.push_str("\\n"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(json, "\\u{:04x}", u32::from(c));
            }
            c => json.push(c),
        }
    }
    json.push('"');
    json
}

fn main() -> io::Result<()> {
    let strictness = if std::env::args().any(|arg| arg == "--default") {
        Strictness::Default
    } else {
        Strictness::Error
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (mode, display) in [(MathMode::Inline, false), (MathMode::Display, true)] {
        let mut records = Vec::new();
        sizes(&mut records, strictness);
        environment_names(&mut records, mode);
        // The other literals do not depend on the mode.
        if !display {
            colors(&mut records);
            numbers(&mut records, strictness);
            preambles(&mut records);
            verbatims(&mut records, strictness);
            verbs(&mut records);
        }
        for Record { prefix, completed } in records {
            writeln!(
                out,
                "{{\"prefix\":{},\"display\":{display},\"accepted\":true,\"completed\":{}}}",
                quote(&prefix),
                quote(&completed)
            )?;
        }
    }
    out.flush()
}
