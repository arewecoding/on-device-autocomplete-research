//! A seeded, grammar-directed random walk, printed as records for
//! `rust/oracle/check-prefixes.mjs`: `{prefix, display, accepted, completed}`,
//! with `macros` when the grammar had host macros.
//!
//! ```sh
//! cargo run --release --example walk -- [--seed N] [--steps N] [--strict=error|default] [--display]
//! ```
//!
//! A step is one piece appended to an accepted source. Each step writes the
//! new source and one random prefix of it. `npm run walk:check` runs it.

#[path = "../tests/support/walker.rs"]
mod walker;

use std::fmt::Write as _;
use std::io::{self, Write};

use katex_complete::grammar::{Analysis, Strictness, analyze};
use katex_complete::{MathMode, PositionEncoding};
use walker::{HOSTS, Visit, Walker};

/// Long enough for deep nesting, short enough for thousands of walks.
const MAX_BYTES: usize = 600;

fn main() -> io::Result<()> {
    let (mut seed, mut steps) = (1, 1000);
    let mut strictness = Strictness::Default;
    let mut mode = MathMode::Inline;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || {
            args.next()
                .and_then(|n| n.parse::<u64>().ok())
                .ok_or_else(|| invalid(format!("{arg} takes a number")))
        };
        match arg.as_str() {
            "--seed" => seed = number()?,
            "--steps" => steps = number()?,
            "--strict=error" => strictness = Strictness::Error,
            "--strict=default" => strictness = Strictness::Default,
            "--display" => mode = MathMode::Display,
            _ => return Err(invalid(format!("unknown option {arg}"))),
        }
    }

    let mut walker = Walker::new(seed, mode, strictness, MAX_BYTES);
    let mut out = io::BufWriter::new(io::stdout().lock());
    let display = mode == MathMode::Display;
    for _ in 0..steps {
        let Visit {
            source,
            analysis,
            cut,
            hosted,
        } = walker.visit();
        record(&mut out, &source, &analysis, display, hosted)?;
        if cut < source.len() {
            let grammar = walker.grammar(hosted);
            let analysis = analyze(&source, cut, PositionEncoding::Utf8, grammar);
            record(&mut out, &source[..cut], &analysis, display, hosted)?;
        }
    }
    out.flush()
}

fn record(
    out: &mut impl Write,
    prefix: &str,
    analysis: &Analysis,
    display: bool,
    hosted: bool,
) -> io::Result<()> {
    let closers = analysis.closers();
    let accepted = analysis.diagnostics.is_empty() && closers.complete;
    let kept = closers
        .replace_partial
        .map_or(prefix, |span| &prefix[..span.start as usize]);
    let mut line = String::from("{\"prefix\":");
    push_string(&mut line, prefix);
    line.push_str(",\"display\":");
    line.push_str(if display { "true" } else { "false" });
    line.push_str(",\"accepted\":");
    line.push_str(if accepted { "true" } else { "false" });
    line.push_str(",\"completed\":");
    push_string(&mut line, &[kept, &closers.suffix].concat());
    if hosted {
        line.push_str(",\"macros\":{");
        for (index, (name, expansion, _)) in HOSTS.iter().enumerate() {
            if index > 0 {
                line.push(',');
            }
            push_string(&mut line, name);
            line.push(':');
            push_string(&mut line, expansion);
        }
        line.push('}');
    }
    line.push('}');
    writeln!(out, "{line}")
}

fn push_string(line: &mut String, text: &str) {
    line.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                line.push('\\');
                line.push(c);
            }
            c if c < ' ' => {
                let _ = write!(line, "\\u{:04x}", u32::from(c));
            }
            c => line.push(c),
        }
    }
    line.push('"');
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
